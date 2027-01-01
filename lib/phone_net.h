/* Internet en teléfonos, donde no hay libcurl: se le pide al sistema. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef __APPLE__
#include <TargetConditionals.h>
#endif
#if defined(__ANDROID__)
#define PHONE
#include <jni.h>
void *SDL_GetAndroidJNIEnv(void);
void *SDL_GetAndroidActivity(void);

/* La clase `Red`, que va dentro del juego (`lib/extra/phone/Red.java`). */
static jclass ph_class(JNIEnv *e) {
    static jclass found;
    if (found) return found;
    jobject me = SDL_GetAndroidActivity();
    if (!me) return NULL;
    jclass kind = (*e)->GetObjectClass(e, me);
    jobject loader = (*e)->CallObjectMethod(e, me, (*e)->GetMethodID(e, kind, "getClassLoader", "()Ljava/lang/ClassLoader;"));
    jclass loads = (*e)->GetObjectClass(e, loader);
    jstring name = (*e)->NewStringUTF(e, "vampire.game.Red");
    jclass c = (*e)->CallObjectMethod(e, loader, (*e)->GetMethodID(e, loads, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;"), name);
    if ((*e)->ExceptionCheck(e)) (*e)->ExceptionClear(e), c = NULL;
    if (c) found = (*e)->NewGlobalRef(e, c);
    (*e)->DeleteLocalRef(e, me), (*e)->DeleteLocalRef(e, kind), (*e)->DeleteLocalRef(e, loader), (*e)->DeleteLocalRef(e, loads), (*e)->DeleteLocalRef(e, name);
    return found;
}
static jbyteArray ph_bytes(JNIEnv *e, const void *data, size_t len) {
    jbyteArray a = (*e)->NewByteArray(e, (jsize)len);
    if (a && len) (*e)->SetByteArrayRegion(e, a, 0, (jsize)len, data);
    return a;
}
/* Copia lo que entregó Java, terminado en cero. */
static char *ph_copy(JNIEnv *e, jbyteArray a, size_t *len) {
    *len = (size_t)(*e)->GetArrayLength(e, a);
    char *out = malloc(*len + 1);
    if (out) (*e)->GetByteArrayRegion(e, a, 0, (jsize)*len, (jbyte *)out), out[*len] = 0;
    return out;
}
#elif defined(__APPLE__) && TARGET_OS_IPHONE
#define PHONE
#include <CFNetwork/CFNetwork.h>
#include <unistd.h>
static CFStringRef ph_text(const char *s) { return CFStringCreateWithCString(NULL, s, kCFStringEncodingUTF8); }
#endif

#ifdef PHONE
__attribute__((unused)) static char *ph_ask(const char *method, const char *url, const char *headers, const void *body, size_t len, double seconds, int *status, char **heads, size_t *size);
__attribute__((unused)) static void *ph_open(const char *host, int port);
__attribute__((unused)) static int64_t ph_send(void *c, const void *data, size_t len);
__attribute__((unused)) static int64_t ph_receive(void *c, void *to, size_t cap);
__attribute__((unused)) static void ph_shut(void *c);
#endif

#if defined(__ANDROID__)
/* Hace un pedido completo. En `status`, el número del sitio, o -1 y en el resultado por qué. */
static char *ph_ask(const char *method, const char *url, const char *headers, const void *body, size_t len, double seconds, int *status, char **heads, size_t *size) {
    *status = -1, *heads = NULL, *size = 0;
    JNIEnv *e = SDL_GetAndroidJNIEnv();
    jclass c = e ? ph_class(e) : NULL;
    if (!c || (*e)->PushLocalFrame(e, 16)) return NULL;
    jmethodID m = (*e)->GetStaticMethodID(e, c, "ask", "([B[B[B[BI)[[B");
    jobjectArray r = (*e)->CallStaticObjectMethod(e, c, m, ph_bytes(e, method, strlen(method)), ph_bytes(e, url, strlen(url)), ph_bytes(e, headers, strlen(headers)), ph_bytes(e, body, len), (jint)(seconds * 1000));
    char *out = NULL;
    if ((*e)->ExceptionCheck(e)) (*e)->ExceptionClear(e), r = NULL;
    if (r) {
        size_t n;
        char *number = ph_copy(e, (*e)->GetObjectArrayElement(e, r, 0), &n);
        if (number) *status = atoi(number);
        free(number);
        *heads = ph_copy(e, (*e)->GetObjectArrayElement(e, r, 1), &n);
        out = ph_copy(e, (*e)->GetObjectArrayElement(e, r, 2), size);
    }
    return (*e)->PopLocalFrame(e, NULL), out;
}
/* Una conexión cifrada, que comprueba con quién habla. */
static void *ph_open(const char *host, int port) {
    JNIEnv *e = SDL_GetAndroidJNIEnv();
    jclass c = e ? ph_class(e) : NULL;
    if (!c || (*e)->PushLocalFrame(e, 8)) return NULL;
    jobject r = (*e)->CallStaticObjectMethod(e, c, (*e)->GetStaticMethodID(e, c, "open", "([BI)Ljava/lang/Object;"), ph_bytes(e, host, strlen(host)), (jint)port);
    if ((*e)->ExceptionCheck(e)) (*e)->ExceptionClear(e), r = NULL;
    void *out = r ? (*e)->NewGlobalRef(e, r) : NULL;
    return (*e)->PopLocalFrame(e, NULL), out;
}
static int64_t ph_send(void *w, const void *data, size_t len) {
    JNIEnv *e = SDL_GetAndroidJNIEnv();
    jclass c = ph_class(e);
    jbyteArray a = ph_bytes(e, data, len);
    jboolean ok = (*e)->CallStaticBooleanMethod(e, c, (*e)->GetStaticMethodID(e, c, "send", "(Ljava/lang/Object;[B)Z"), (jobject)w, a);
    (*e)->DeleteLocalRef(e, a);
    return ok ? (int64_t)len : -1;
}
/* Cuánto llegó: 0 si nada todavía, -1 si se cerró. */
static int64_t ph_receive(void *w, void *to, size_t cap) {
    JNIEnv *e = SDL_GetAndroidJNIEnv();
    jclass c = ph_class(e);
    jbyteArray a = (*e)->CallStaticObjectMethod(e, c, (*e)->GetStaticMethodID(e, c, "receive", "(Ljava/lang/Object;I)[B"), (jobject)w, (jint)cap);
    if (!a) return -1;
    jsize n = (*e)->GetArrayLength(e, a);
    (*e)->GetByteArrayRegion(e, a, 0, n, to), (*e)->DeleteLocalRef(e, a);
    return n;
}
static void ph_shut(void *w) {
    JNIEnv *e = SDL_GetAndroidJNIEnv();
    jclass c = ph_class(e);
    (*e)->CallStaticVoidMethod(e, c, (*e)->GetStaticMethodID(e, c, "shut", "(Ljava/lang/Object;)V"), (jobject)w);
    (*e)->DeleteGlobalRef(e, w);
}
#elif defined(PHONE)
static char *ph_ask(const char *method, const char *url, const char *headers, const void *body, size_t len, double seconds, int *status, char **heads, size_t *size) {
    *status = -1, *heads = NULL, *size = 0;
    CFStringRef verb = ph_text(method), address = ph_text(url);
    CFURLRef u = address ? CFURLCreateWithString(NULL, address, NULL) : NULL;
    CFHTTPMessageRef q = u && verb ? CFHTTPMessageCreateRequest(NULL, verb, u, kCFHTTPVersion1_1) : NULL;
    char *out = NULL;
    size_t cap = 0;
    CFReadStreamRef s = NULL;
    if (!q) {
        out = strdup("la dirección está mal escrita");
        goto done;
    }
    for (const char *p = headers, *end; *p && (end = strstr(p, "\r\n")); p = end + 2) {
        const char *colon = memchr(p, ':', (size_t)(end - p));
        if (!colon) continue;
        const char *from = colon + 1;
        while (*from == ' ') from++;
        CFStringRef k = CFStringCreateWithBytes(NULL, (const UInt8 *)p, colon - p, kCFStringEncodingUTF8, false), v = CFStringCreateWithBytes(NULL, (const UInt8 *)from, end - from, kCFStringEncodingUTF8, false);
        if (k && v) CFHTTPMessageSetHeaderFieldValue(q, k, v);
        if (k) CFRelease(k);
        if (v) CFRelease(v);
    }
    if (len) {
        CFDataRef d = CFDataCreate(NULL, body, (CFIndex)len);
        CFHTTPMessageSetBody(q, d), CFRelease(d);
    }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    s = CFReadStreamCreateForHTTPRequest(NULL, q);
    CFReadStreamSetProperty(s, kCFStreamPropertyHTTPShouldAutoredirect, kCFBooleanTrue);
    bool open = CFReadStreamOpen(s);
    CFAbsoluteTime last = CFAbsoluteTimeGetCurrent() + seconds;
    bool late = false;
    while (open) {
        CFStreamStatus now = CFReadStreamGetStatus(s);
        if (now == kCFStreamStatusAtEnd || now == kCFStreamStatusError || now == kCFStreamStatusClosed) break;
        if ((late = CFAbsoluteTimeGetCurrent() > last)) break;
        if (!CFReadStreamHasBytesAvailable(s)) {
            usleep(1000);
            continue;
        }
        if (cap - *size < 65536) {
            char *more = cap < (512u << 20) ? realloc(out, (cap = cap ? cap * 2 : 131072) + 1) : NULL;
            if (!more) break;
            out = more;
        }
        CFIndex n = CFReadStreamRead(s, (UInt8 *)out + *size, (CFIndex)(cap - *size));
        if (n > 0) *size += (size_t)n;
    }
    CFHTTPMessageRef r = late ? NULL : (CFHTTPMessageRef)CFReadStreamCopyProperty(s, kCFStreamPropertyHTTPResponseHeader);
#pragma clang diagnostic pop
    if (r && CFReadStreamGetStatus(s) != kCFStreamStatusError) {
        *status = (int)CFHTTPMessageGetResponseStatusCode(r);
        CFDictionaryRef all = CFHTTPMessageCopyAllHeaderFields(r);
        CFIndex n = all ? CFDictionaryGetCount(all) : 0;
        const void **k = calloc((size_t)n * 2 + 1, sizeof *k);
        char *h = calloc(1, 65536);
        size_t at = 0;
        if (k && h && n) {
            CFDictionaryGetKeysAndValues(all, k, k + n);
            for (CFIndex i = 0; i < n; i++) {
                char a[256], b[8192];
                if (CFStringGetCString(k[i], a, sizeof a, kCFStringEncodingUTF8) && CFStringGetCString(k[n + i], b, sizeof b, kCFStringEncodingUTF8) && at + strlen(a) + strlen(b) + 5 < 65536)
                    at += (size_t)sprintf(h + at, "%s: %s\r\n", a, b);
            }
        }
        free(k), *heads = h;
        if (all) CFRelease(all);
        if (out) out[*size] = 0;
    } else free(out), *size = 0, out = strdup(late ? "tardó demasiado" : "el sitio no respondió");
    if (r) CFRelease(r);
    CFReadStreamClose(s);
done:
    if (s) CFRelease(s);
    if (q) CFRelease(q);
    if (u) CFRelease(u);
    if (address) CFRelease(address);
    if (verb) CFRelease(verb);
    return out;
}
typedef struct { CFReadStreamRef in; CFWriteStreamRef out; } Cable;
static void ph_shut(void *w) {
    Cable *c = w;
    CFReadStreamClose(c->in), CFWriteStreamClose(c->out), CFRelease(c->in), CFRelease(c->out), free(c);
}
static void *ph_open(const char *host, int port) {
    Cable *c = calloc(1, sizeof *c);
    CFStringRef name = ph_text(host);
    CFStreamCreatePairWithSocketToHost(NULL, name, (UInt32)port, &c->in, &c->out);
    CFRelease(name);
    CFReadStreamSetProperty(c->in, kCFStreamPropertySocketSecurityLevel, kCFStreamSocketSecurityLevelNegotiatedSSL);
    CFWriteStreamSetProperty(c->out, kCFStreamPropertySocketSecurityLevel, kCFStreamSocketSecurityLevelNegotiatedSSL);
    CFAbsoluteTime last = CFAbsoluteTimeGetCurrent() + 10;
    bool ok = CFReadStreamOpen(c->in) && CFWriteStreamOpen(c->out);
    while (ok && !CFWriteStreamCanAcceptBytes(c->out)) {
        CFStreamStatus now = CFWriteStreamGetStatus(c->out);
        if (now == kCFStreamStatusError || now == kCFStreamStatusClosed || CFAbsoluteTimeGetCurrent() > last) ok = false;
        else usleep(2000);
    }
    return ok ? c : (ph_shut(c), NULL);
}
static int64_t ph_send(void *w, const void *data, size_t len) {
    Cable *c = w;
    if (CFWriteStreamCanAcceptBytes(c->out)) return CFWriteStreamWrite(c->out, data, (CFIndex)len);
    return CFWriteStreamGetStatus(c->out) == kCFStreamStatusError ? -1 : 0;
}
static int64_t ph_receive(void *w, void *to, size_t cap) {
    Cable *c = w;
    if (CFReadStreamHasBytesAvailable(c->in)) {
        CFIndex n = CFReadStreamRead(c->in, to, (CFIndex)cap);
        return n > 0 ? n : -1;
    }
    CFStreamStatus now = CFReadStreamGetStatus(c->in);
    return now == kCFStreamStatusAtEnd || now == kCFStreamStatusError || now == kCFStreamStatusClosed ? -1 : 0;
}
#endif
