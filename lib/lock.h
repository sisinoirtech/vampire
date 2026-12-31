/* Un candado, para lo que las tareas en paralelo comparten sin remedio. */
#ifdef _WIN32
#include <windows.h>
static SRWLOCK lock_door = SRWLOCK_INIT;
static void lock(void) { AcquireSRWLockExclusive(&lock_door); }
static void unlock(void) { ReleaseSRWLockExclusive(&lock_door); }
#else
#include <pthread.h>
static pthread_mutex_t lock_door = PTHREAD_MUTEX_INITIALIZER;
static void lock(void) { pthread_mutex_lock(&lock_door); }
static void unlock(void) { pthread_mutex_unlock(&lock_door); }
#endif
