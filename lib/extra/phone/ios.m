// Lo que hace falta en iOS antes de empezar el juego.
#import <Foundation/Foundation.h>
#import <OpenGLES/EAGL.h>
#import <objc/runtime.h>
#include <unistd.h>
int SDL_RunApp(int argc, char **argv, int (*start)(int, char **), void *reserved);
int vampire_main(int argc, char **argv);

// SDL pide OpenGL ES 2, y el 3D necesita la 3, que también entiende todo lo de la 2.
static id (*before)(id, SEL, EAGLRenderingAPI, EAGLSharegroup *);
static id newer(id me, SEL name, EAGLRenderingAPI api, EAGLSharegroup *group) {
    id made = before(me, name, api == kEAGLRenderingAPIOpenGLES2 ? kEAGLRenderingAPIOpenGLES3 : api, group);
    return made ? made : before([EAGLContext alloc], name, api, group);
}

static int start(int argc, char **argv) {
    // La carpeta donde el juego puede escribir.
    chdir([NSHomeDirectory() stringByAppendingPathComponent:@"Documents"].fileSystemRepresentation);
    return vampire_main(argc, argv);
}

#undef main
int main(int argc, char **argv) {
    Method m = class_getInstanceMethod([EAGLContext class], @selector(initWithAPI:sharegroup:));
    if (m) before = (void *)method_setImplementation(m, (IMP)newer);
    return SDL_RunApp(argc, argv, start, NULL);
}
