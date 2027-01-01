/* Ejecuta otros programas y recoge lo que escriben. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "lock.h"
#ifdef _WIN32
#include <windows.h>
#else
#include <errno.h>
#include <signal.h>
#include <sys/wait.h>
#include <unistd.h>
#endif

/* Cada tarea abre los suyos. */
static _Thread_local char **words;
static _Thread_local int count;
static _Thread_local char *output;
static _Thread_local size_t length;
static _Thread_local const char *problem;

void proc_start(void) {
    for (int i = 0; i < count; i++) free(words[i]);
    count = 0;
}

void proc_word(const char *word) {
    words = realloc(words, (size_t)(count + 2) * sizeof *words);
    if (!words) abort();
    words[count] = malloc(strlen(word) + 1);
    if (!words[count]) abort();
    strcpy(words[count++], word);
    words[count] = NULL;
}

static void take(const char *data, size_t n) {
    output = realloc(output, length + n + 1);
    if (!output) abort();
    /* Un texto de C termina en el primer cero. */
    for (size_t i = 0; i < n; i++)
        if (data[i]) output[length++] = data[i];
    output[length] = 0;
}

const char *proc_output(void) { return output ? output : ""; }
const char *proc_problem(void) { return problem; }

#ifdef _WIN32
/* Windows recibe todo en un solo texto: las palabras con espacios van entre
 * comillas, con las reglas que usan los programas para separarlas. */
static wchar_t *command_line(void) {
    size_t size = 1;
    for (int i = 0; i < count; i++) size += strlen(words[i]) * 2 + 3;
    char *line = malloc(size), *to = line;
    if (!line) abort();
    for (int i = 0; i < count; i++) {
        if (i) *to++ = ' ';
        if (words[i][0] && !strpbrk(words[i], " \t\"")) {
            to += sprintf(to, "%s", words[i]);
            continue;
        }
        *to++ = '"';
        int slashes = 0;
        for (const char *p = words[i];; p++) {
            if (*p == '\\') {
                slashes++;
                continue;
            }
            int n = !*p ? slashes * 2 : *p == '"' ? slashes * 2 + 1 : slashes;
            while (n--) *to++ = '\\';
            slashes = 0;
            if (!*p) break;
            *to++ = *p;
        }
        *to++ = '"';
    }
    *to = 0;
    int n = MultiByteToWideChar(CP_UTF8, 0, line, -1, NULL, 0);
    wchar_t *wide = malloc((size_t)n * sizeof *wide);
    if (!wide) abort();
    MultiByteToWideChar(CP_UTF8, 0, line, -1, wide, n);
    free(line);
    return wide;
}

int64_t proc_run(void) {
    length = 0, problem = "";
    take("", 0);
    SECURITY_ATTRIBUTES share = {sizeof share, NULL, TRUE};
    HANDLE in, out;
    /* De a uno: si no, un programa recibiría también la conexión de otro. */
    lock();
    if (!CreatePipe(&in, &out, &share, 0)) return unlock(), problem = "el sistema no pudo conectarlo", -1;
    SetHandleInformation(in, HANDLE_FLAG_INHERIT, 0);
    STARTUPINFOW start = {.cb = sizeof start, .dwFlags = STARTF_USESTDHANDLES, .hStdOutput = out, .hStdError = out};
    start.hStdInput = GetStdHandle(STD_INPUT_HANDLE);
    PROCESS_INFORMATION child;
    wchar_t *line = command_line();
    BOOL ok = CreateProcessW(NULL, line, NULL, NULL, TRUE, 0, NULL, NULL, &start, &child);
    free(line), CloseHandle(out);
    unlock();
    if (!ok) {
        problem = GetLastError() == ERROR_FILE_NOT_FOUND ? "no existe" : "el sistema no pudo abrirlo";
        CloseHandle(in);
        return -1;
    }
    char b[4096];
    DWORD n, code = 1;
    while (ReadFile(in, b, sizeof b, &n, NULL) && n) take(b, n);
    CloseHandle(in);
    WaitForSingleObject(child.hProcess, INFINITE);
    GetExitCodeProcess(child.hProcess, &code);
    CloseHandle(child.hProcess), CloseHandle(child.hThread);
    return (int64_t)code;
}
#else
int64_t proc_run(void) {
    int out[2], fail[2];
    length = 0, problem = "";
    take("", 0);
    /* De a uno: si no, un programa recibiría también la conexión de otro. */
    lock();
    if (pipe(out)) return problem = strerror(errno), unlock(), -1;
    if (pipe(fail)) return problem = strerror(errno), close(out[0]), close(out[1]), unlock(), -1;
    pid_t child = fork();
    if (child < 0) return problem = strerror(errno), close(out[0]), close(out[1]), close(fail[0]), close(fail[1]), unlock(), -1;
    if (child == 0) {
        dup2(out[1], 1), dup2(out[1], 2);
        close(out[0]), close(out[1]), close(fail[0]);
        /* Por aquí se sabe si no se pudo abrir. Si se abre, se cierra solo:
         * nadie más tiene el otro lado. */
        int end = fail[1];
        if (end != 3 && dup2(end, 3) == 3) close(end), end = 3;
        extern int fcntl(int, int, ...);
        fcntl(end, 2 /* F_SETFD */, 1 /* FD_CLOEXEC */);
        signal(SIGSEGV, SIG_DFL), signal(SIGPIPE, SIG_DFL);
        execvp(words[0], words);
        int e = errno;
        if (write(end, &e, sizeof e)) {}
        _exit(127);
    }
    close(out[1]), close(fail[1]);
    unlock();
    int e = 0, status = 0;
    bool failed = read(fail[0], &e, sizeof e) == sizeof e;
    close(fail[0]);
    char b[4096];
    for (;;) {
        ssize_t n = read(out[0], b, sizeof b);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) break;
        take(b, (size_t)n);
    }
    close(out[0]);
    while (waitpid(child, &status, 0) < 0 && errno == EINTR) {}
    if (failed) return problem = e == ENOENT ? "no existe" : e == EACCES ? "no hay permiso para abrirlo" : strerror(e), -1;
    return WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status);
}
#endif

/* Lo abre y sigue, sin esperar ni leer lo que escribe. */
bool proc_spawn(void) {
    problem = "";
#ifdef _WIN32
    STARTUPINFOW start = {.cb = sizeof start};
    PROCESS_INFORMATION child;
    wchar_t *line = command_line();
    BOOL ok = CreateProcessW(NULL, line, NULL, NULL, FALSE, 0x08000000 /* sin ventana */, NULL, NULL, &start, &child);
    free(line);
    if (!ok) return problem = GetLastError() == ERROR_FILE_NOT_FOUND ? "no existe" : "el sistema no pudo abrirlo", false;
    CloseHandle(child.hProcess), CloseHandle(child.hThread);
    return true;
#else
    int fail[2];
    lock();
    if (pipe(fail)) return problem = strerror(errno), unlock(), false;
    pid_t child = fork();
    if (child < 0) return problem = strerror(errno), close(fail[0]), close(fail[1]), unlock(), false;
    if (child == 0) {
        /* Un hijo del hijo: así queda suelto y nadie tiene que esperarlo. */
        if (fork() > 0) _exit(0);
        extern int fcntl(int, int, ...);
        extern int open(const char *, int, ...);
        close(fail[0]), fcntl(fail[1], 2 /* F_SETFD */, 1 /* FD_CLOEXEC */);
        int none = open("/dev/null", 2 /* O_RDWR */);
        if (none >= 0) dup2(none, 0), dup2(none, 1), dup2(none, 2);
        signal(SIGSEGV, SIG_DFL), signal(SIGPIPE, SIG_DFL);
        execvp(words[0], words);
        int e = errno;
        if (write(fail[1], &e, sizeof e)) {}
        _exit(127);
    }
    close(fail[1]);
    unlock();
    int e = 0, status;
    while (waitpid(child, &status, 0) < 0 && errno == EINTR) {}
    bool failed = read(fail[0], &e, sizeof e) == sizeof e;
    close(fail[0]);
    if (failed) problem = e == ENOENT ? "no existe" : e == EACCES ? "no hay permiso para abrirlo" : strerror(e);
    return !failed;
#endif
}

// Si este procesador es ARM.
bool proc_arm(void) {
#if defined(__aarch64__) || defined(_M_ARM64)
    return true;
#else
    return false;
#endif
}
