
/* ---- Tareas en paralelo ----
 *
 * Cada tarea corre en un hilo con su propia memoria. Lo que recibe y lo que
 * entrega se copia entero, así que dos hilos nunca usan el mismo valor y no
 * hace falta cuidar los contadores. Lo único compartido es lo de aquí abajo,
 * siempre bajo un mismo candado.
 *
 * Los hilos se reutilizan. Si todos están ocupados se crea otro: una tarea puede
 * esperar a otra sin trabar a nadie. */
#ifdef _WIN32
static SRWLOCK vp_door = SRWLOCK_INIT;
static CONDITION_VARIABLE vp_bell = CONDITION_VARIABLE_INIT;
static void vp_lock(void) { AcquireSRWLockExclusive(&vp_door); }
static void vp_unlock(void) { ReleaseSRWLockExclusive(&vp_door); }
static void vp_sleep(void) { SleepConditionVariableSRW(&vp_bell, &vp_door, INFINITE, 0); }
static void vp_wake(void) { WakeAllConditionVariable(&vp_bell); }
#else
#include <pthread.h>
static pthread_mutex_t vp_door = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t vp_bell = PTHREAD_COND_INITIALIZER;
static void vp_lock(void) { pthread_mutex_lock(&vp_door); }
static void vp_unlock(void) { pthread_mutex_unlock(&vp_door); }
#ifdef __EMSCRIPTEN__
static void vp_sleep(void) { vp_fail("parallel", "en el navegador una tarea no puede esperar a otra que empieza después"); }
#else
static void vp_sleep(void) { pthread_cond_wait(&vp_bell, &vp_door); }
#endif
static void vp_wake(void) { pthread_cond_broadcast(&vp_bell); }
#endif

static VpJob *vp_first, *vp_last;
static int vp_busy, vp_queued, vp_threads;

/* Quien suelta un trabajo de último, lo libera. */
static void vp_job_end(VpJob *j) {
    if (j->output) j->discard(j);
    free(j);
}

static void vp_work(void) {
    vp_in_task = true;
    vp_lock();
    for (;;) {
        while (!vp_first) vp_sleep();
        VpJob *j = vp_first;
        vp_first = j->next, vp_queued--, vp_busy++;
        if (!vp_first) vp_last = NULL;
        vp_unlock();
        j->run(j);
        vp_flush();
        vp_lock();
        j->done = true, vp_busy--;
        bool last = --j->owners == 0;
        vp_wake();
        if (last) vp_unlock(), vp_job_end(j), vp_lock();
    }
}

#ifdef _WIN32
static DWORD WINAPI vp_thread(void *unused) {
    (void)unused;
    ULONG reserve = 65536;
    SetThreadStackGuarantee(&reserve);
    vp_work();
    return 0;
}
static bool vp_new_thread(void) {
    HANDLE h = CreateThread(NULL, 8 << 20, vp_thread, NULL, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL);
    if (h) CloseHandle(h);
    return h != NULL;
}
#else
static void *vp_thread(void *unused) {
    (void)unused;
    /* Para poder avisar cuando se agota la pila de este hilo. */
    stack_t s = {0};
    s.ss_size = 65536, s.ss_sp = vp_malloc(s.ss_size);
    sigaltstack(&s, NULL);
    vp_work();
    return NULL;
}
static bool vp_new_thread(void) {
    pthread_t t;
    pthread_attr_t a;
    pthread_attr_init(&a);
    pthread_attr_setstacksize(&a, 8 << 20);
    pthread_attr_setdetachstate(&a, PTHREAD_CREATE_DETACHED);
    bool ok = pthread_create(&t, &a, vp_thread, NULL) == 0;
    pthread_attr_destroy(&a);
    return ok;
}
#endif

static VpJob *vp_job_start(void (*run)(VpJob *), void (*discard)(VpJob *), VpFn *input) {
    VpJob *j = calloc(1, sizeof *j);
    if (!j) vp_no_memory();
    j->run = run, j->discard = discard, j->input = input, j->owners = 2;
    vp_flush();
#ifdef __EMSCRIPTEN__
    /* En una página hay un solo hilo: la tarea se hace ahora mismo. */
    vp_in_task = true, j->run(j), vp_in_task = false;
    return j->done = true, j->owners = 1, j;
#endif
    vp_lock();
    if (vp_last) vp_last->next = j;
    else vp_first = j;
    vp_last = j, vp_queued++;
    if (vp_threads - vp_busy < vp_queued) {
        if (vp_new_thread()) vp_threads++;
        else if (!vp_threads) vp_unlock(), vp_fail("parallel", "el sistema no permite crear más hilos");
    }
    vp_wake();
    vp_unlock();
    return j;
}

/* Si ya terminó. Con `wait`, espera hasta que termine. */
static bool vp_job_ready(VpJob *j, bool wait) {
    if (wait) vp_flush();
    vp_lock();
    while (wait && !j->done) vp_sleep();
    bool done = j->done;
    vp_unlock();
    return done;
}

static void vp_job_leave(VpJob *j) {
    vp_lock();
    bool last = --j->owners == 0;
    vp_unlock();
    if (last) vp_job_end(j);
}

/* ---- Canales: una fila de valores entre tareas ---- */

static VpChannel *vp_channel_new(void) {
    VpChannel *c = calloc(1, sizeof *c);
    if (!c) vp_no_memory();
    c->owners = 1;
    return c;
}

static void vp_channel_join(VpChannel *c) { vp_lock(), c->owners++, vp_unlock(); }

/* `true` si era el último: hay que vaciarlo y liberarlo. */
static bool vp_channel_leave(VpChannel *c) {
    vp_lock();
    bool last = --c->owners == 0;
    vp_wake();
    vp_unlock();
    return last;
}

/* `false` si el canal está cerrado. */
static bool vp_channel_put(VpChannel *c, void *value) {
    VpNode *n = malloc(sizeof *n);
    if (!n) vp_no_memory();
    n->value = value, n->next = NULL;
    vp_lock();
    bool ok = !c->closed;
    if (ok) {
        if (c->last) c->last->next = n;
        else c->first = n;
        c->last = n;
        vp_wake();
    }
    vp_unlock();
    if (!ok) free(n);
    return ok;
}

/* El próximo valor, o NULL si no hay. Con `wait` espera, salvo que esté cerrado
 * o que nadie más pueda enviar. */
static void *vp_channel_take(VpChannel *c, bool wait) {
    if (wait) vp_flush();
    vp_lock();
    while (wait && !c->first && !c->closed && c->owners > 1) vp_sleep();
    VpNode *n = c->first;
    if (n) {
        c->first = n->next;
        if (!c->first) c->last = NULL;
    }
    vp_unlock();
    void *value = n ? n->value : NULL;
    free(n);
    return value;
}

static void vp_channel_close(VpChannel *c) { vp_lock(), c->closed = true, vp_wake(), vp_unlock(); }

static int64_t vp_cores(void) {
#ifdef _WIN32
    SYSTEM_INFO i;
    GetSystemInfo(&i);
    return i.dwNumberOfProcessors;
#else
    long n = sysconf(_SC_NPROCESSORS_ONLN);
    return n > 0 ? n : 1;
#endif
}
