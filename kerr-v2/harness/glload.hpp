#pragma once
#include "osmesa_shim.h"
#include <GL/gl.h>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>
#define GLAPI_(T,N) static T N=nullptr;
typedef char GLchar_;
typedef GLuint (*PFNCS)(GLenum);typedef void (*PFNSS)(GLuint,GLsizei,const GLchar_*const*,const GLint*);typedef void (*PFNCOMP)(GLuint);
typedef void (*PFNGSIV)(GLuint,GLenum,GLint*);typedef void (*PFNGSIL)(GLuint,GLsizei,GLsizei*,GLchar_*);typedef GLuint (*PFNCP)();
typedef void (*PFNAS)(GLuint,GLuint);typedef void (*PFNLP)(GLuint);typedef void (*PFNUP)(GLuint);typedef GLint (*PFNGUL)(GLuint,const GLchar_*);
typedef void (*PFNU1F)(GLint,GLfloat);typedef void (*PFNU2F)(GLint,GLfloat,GLfloat);typedef void (*PFNU3F)(GLint,GLfloat,GLfloat,GLfloat);typedef void (*PFNU4F)(GLint,GLfloat,GLfloat,GLfloat,GLfloat);
typedef void (*PFNU4FV)(GLint,GLsizei,const GLfloat*);typedef void (*PFNU1I)(GLint,GLint);
typedef void (*PFNGVA)(GLsizei,GLuint*);typedef void (*PFNBVA)(GLuint);
typedef void (*PFNGFB)(GLsizei,GLuint*);typedef void (*PFNBFB)(GLenum,GLuint);typedef void (*PFNFBT)(GLenum,GLenum,GLenum,GLuint,GLint);typedef GLenum (*PFNCFS)(GLenum);
typedef void (*PFNGPIV)(GLuint,GLenum,GLint*);typedef void (*PFNGPIL)(GLuint,GLsizei,GLsizei*,GLchar_*);
#define GL_FRAGMENT_SHADER 0x8B30
#define GL_VERTEX_SHADER 0x8B31
#define GL_COMPILE_STATUS 0x8B81
#define GL_LINK_STATUS 0x8B82
#define GL_INFO_LOG_LENGTH 0x8B84
#define GL_FRAMEBUFFER 0x8D40
#define GL_COLOR_ATTACHMENT0 0x8CE0
#define GL_RGBA32F 0x8814
#define GL_FRAMEBUFFER_COMPLETE 0x8CD5
#define GL_TEXTURE_2D 0x0DE1
GLAPI_(PFNCS,glCreateShader)GLAPI_(PFNSS,glShaderSource)GLAPI_(PFNCOMP,glCompileShader)GLAPI_(PFNGSIV,glGetShaderiv)GLAPI_(PFNGSIL,glGetShaderInfoLog)
GLAPI_(PFNCP,glCreateProgram)GLAPI_(PFNAS,glAttachShader)GLAPI_(PFNLP,glLinkProgram)GLAPI_(PFNUP,glUseProgram)GLAPI_(PFNGUL,glGetUniformLocation)
GLAPI_(PFNU1F,glUniform1f)GLAPI_(PFNU2F,glUniform2f)GLAPI_(PFNU3F,glUniform3f)GLAPI_(PFNU4F,glUniform4f)GLAPI_(PFNU4FV,glUniform4fv)GLAPI_(PFNU1I,glUniform1i)
GLAPI_(PFNGVA,glGenVertexArrays)GLAPI_(PFNBVA,glBindVertexArray)GLAPI_(PFNGFB,glGenFramebuffers)GLAPI_(PFNBFB,glBindFramebuffer)GLAPI_(PFNFBT,glFramebufferTexture2D)GLAPI_(PFNCFS,glCheckFramebufferStatus)
GLAPI_(PFNGPIV,glGetProgramiv)GLAPI_(PFNGPIL,glGetProgramInfoLog)
#define LOAD(n) n=(decltype(n))OSMesaGetProcAddress(#n); if(!n){fprintf(stderr,"missing %s\n",#n);exit(2);}
struct GLH{OSMesaContext ctx;std::vector<unsigned char> buf;int W,H;
 bool init(int w,int h){W=w;H=h;buf.assign((size_t)w*h*4,0);
  int attr[]={OSMESA_FORMAT,OSMESA_RGBA,OSMESA_DEPTH_BITS,0,OSMESA_STENCIL_BITS,0,OSMESA_ACCUM_BITS,0,OSMESA_PROFILE,OSMESA_CORE_PROFILE,OSMESA_CONTEXT_MAJOR_VERSION,3,OSMESA_CONTEXT_MINOR_VERSION,3,0};
  ctx=OSMesaCreateContextAttribs(attr,nullptr);if(!ctx){fprintf(stderr,"no ctx\n");return false;}
  if(!OSMesaMakeCurrent(ctx,buf.data(),GL_UNSIGNED_BYTE,w,h)){fprintf(stderr,"makecurrent failed\n");return false;}
  LOAD(glCreateShader)LOAD(glShaderSource)LOAD(glCompileShader)LOAD(glGetShaderiv)LOAD(glGetShaderInfoLog)LOAD(glCreateProgram)LOAD(glAttachShader)LOAD(glLinkProgram)LOAD(glUseProgram)LOAD(glGetUniformLocation)
  LOAD(glUniform1f)LOAD(glUniform2f)LOAD(glUniform3f)LOAD(glUniform4f)LOAD(glUniform4fv)LOAD(glUniform1i)LOAD(glGenVertexArrays)LOAD(glBindVertexArray)LOAD(glGenFramebuffers)LOAD(glBindFramebuffer)LOAD(glFramebufferTexture2D)LOAD(glCheckFramebufferStatus)LOAD(glGetProgramiv)LOAD(glGetProgramInfoLog)
  return true;}
};
static GLuint compile(GLenum type,const char*src){GLuint s=glCreateShader(type);glShaderSource(s,1,&src,nullptr);glCompileShader(s);GLint ok;glGetShaderiv(s,GL_COMPILE_STATUS,&ok);
 if(!ok){char log[8192];glGetShaderInfoLog(s,8192,nullptr,log);fprintf(stderr,"SHADER COMPILE ERROR:\n%s\n",log);exit(3);}return s;}
