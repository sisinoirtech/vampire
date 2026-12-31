//! Memoria para el compilador.
//!
//! `vampire` revisa el código y termina, así que devolver cada trocito de
//! memoria por separado es trabajo perdido. Los pedidos chicos se cortan uno
//! tras otro de un bloque grande de cada hilo, y el sistema recupera todo al
//! cerrar. Los pedidos grandes, como las listas que crecen, sí se devuelven.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

const CHUNK: usize = 1 << 20;
const LARGE: usize = 32 << 10;
const MAX_ALIGN: usize = 16;

pub struct Arena;

thread_local! {
    /// Desde dónde y hasta dónde queda libre el bloque de este hilo.
    static FREE: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

fn is_small(l: Layout) -> bool {
    l.size() < LARGE && l.align() <= MAX_ALIGN
}

// Seguridad: cada pedido chico recibe un tramo propio y alineado de un bloque
// que nunca se libera; los demás pasan tal cual al asignador del sistema. El
// tamaño decide el camino, y `dealloc` y `realloc` reciben el mismo tamaño con
// que se pidió, así que un puntero nunca llega al asignador equivocado.
unsafe impl GlobalAlloc for Arena {
    #[inline]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !is_small(l) {
            return System.alloc(l);
        }
        FREE.with(|free| {
            let (start, end) = free.get();
            let at = (start + l.align() - 1) & !(l.align() - 1);
            if at + l.size() <= end && start != 0 {
                free.set((at + l.size(), end));
                return at as *mut u8;
            }
            let chunk = System.alloc(Layout::from_size_align_unchecked(CHUNK, MAX_ALIGN));
            if !chunk.is_null() {
                free.set((chunk as usize + l.size(), chunk as usize + CHUNK));
            }
            chunk
        })
    }

    #[inline]
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if !is_small(l) {
            System.dealloc(p, l);
        }
    }

    #[inline]
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let new = Layout::from_size_align_unchecked(size, l.align());
        if !is_small(l) && !is_small(new) {
            return System.realloc(p, l, size);
        }
        // Si fue lo último que se entregó, basta con mover el límite.
        if is_small(l) && is_small(new) {
            let grown = FREE.with(|free| {
                let (start, end) = free.get();
                let fits = p as usize + l.size() == start && p as usize + size <= end;
                if fits {
                    free.set((p as usize + size, end));
                }
                fits
            });
            if grown {
                return p;
            }
        }
        let q = self.alloc(new);
        if !q.is_null() {
            std::ptr::copy_nonoverlapping(p, q, l.size().min(size));
            self.dealloc(p, l);
        }
        q
    }
}

/// Función de dispersión simple y rápida para nombres cortos.
#[derive(Default, Clone, Copy)]
pub struct FastHash(u64);

impl std::hash::Hasher for FastHash {
    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut b = [0; 8];
            b[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_le_bytes(b));
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(n as u64);
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn finish(&self) -> u64 {
        // La tabla usa los bits altos y bajos; así ambos quedan mezclados.
        self.0 ^ (self.0 >> 29)
    }
}

pub type FastBuild = std::hash::BuildHasherDefault<FastHash>;
pub type HashMap<K, V> = std::collections::HashMap<K, V, FastBuild>;
pub type HashSet<K> = std::collections::HashSet<K, FastBuild>;
