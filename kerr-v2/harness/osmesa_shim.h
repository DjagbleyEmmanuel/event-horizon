#pragma once
// Minimal OSMesa declarations for the test harness (the distro lacks libosmesa6-dev headers).
typedef struct OSMesaContextRec *OSMesaContext;
typedef void (*OSMesaProc)(void);

#define OSMESA_FORMAT             0x20
#define OSMESA_DEPTH_BITS         0x30
#define OSMESA_STENCIL_BITS       0x31
#define OSMESA_ACCUM_BITS         0x32
#define OSMESA_PROFILE            0x1000
#define OSMESA_CONTEXT_MAJOR_VERSION 0x1001
#define OSMESA_CONTEXT_MINOR_VERSION 0x1002
#define OSMESA_CORE_PROFILE       0x2000
#define OSMESA_COMPAT_PROFILE     0x2001
#define OSMESA_RGBA               0x1908

#ifdef __cplusplus
extern "C" {
#endif
OSMesaContext OSMesaCreateContextAttribs(const int *attribs, OSMesaContext sharelist);
int OSMesaMakeCurrent(OSMesaContext ctx, void *buffer, int type, int width, int height);
void OSMesaDestroyContext(OSMesaContext ctx);
OSMesaProc OSMesaGetProcAddress(const char *funcName);
#ifdef __cplusplus
}
#endif
