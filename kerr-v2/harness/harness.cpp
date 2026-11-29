#include "glload.hpp"
#include <map>
#include <fstream>
#include <sstream>
#include <chrono>
typedef void (*PFNGENTEX)(GLsizei,GLuint*);
static std::map<std::string,std::vector<double>> U;
static std::string slurp(const char*p){std::ifstream f(p);std::stringstream s;s<<f.rdbuf();return s.str();}
int main(int argc,char**argv){
 if(argc<4){fprintf(stderr,"usage: harness shader.glsl scene.txt out.f32 [jitter_frames]\n");return 1;}
 {std::ifstream f(argv[2]);std::string line;while(std::getline(f,line)){std::istringstream ss(line);std::string k;ss>>k;double v;std::vector<double> vs;while(ss>>v)vs.push_back(v);U[k]=vs;}}
 int W=(int)U["W"][0],H=(int)U["H"][0];GLH g;if(!g.init(W,H))return 1;
 printf("GL: %s | %s\n",glGetString(GL_VERSION),glGetString(GL_RENDERER));
 std::string fsrc=slurp(argv[1]);
 const char*vs="#version 330 core\nvoid main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}";
 GLuint prog=glCreateProgram();glAttachShader(prog,compile(GL_VERTEX_SHADER,vs));glAttachShader(prog,compile(GL_FRAGMENT_SHADER,fsrc.c_str()));glLinkProgram(prog);
 GLint ok;glGetProgramiv(prog,GL_LINK_STATUS,&ok);if(!ok){char log[4096];glGetProgramInfoLog(prog,4096,nullptr,log);fprintf(stderr,"LINK ERROR %s\n",log);return 3;}
 glUseProgram(prog);
 GLuint vao;glGenVertexArrays(1,&vao);glBindVertexArray(vao);
 GLuint tex,fbo;glGenTextures(1,&tex);glBindTexture(GL_TEXTURE_2D,tex);glTexImage2D(GL_TEXTURE_2D,0,GL_RGBA32F,W,H,0,GL_RGBA,GL_FLOAT,nullptr);
 glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MIN_FILTER,GL_NEAREST);glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MAG_FILTER,GL_NEAREST);
 glGenFramebuffers(1,&fbo);glBindFramebuffer(GL_FRAMEBUFFER,fbo);glFramebufferTexture2D(GL_FRAMEBUFFER,GL_COLOR_ATTACHMENT0,GL_TEXTURE_2D,tex,0);
 if(glCheckFramebufferStatus(GL_FRAMEBUFFER)!=GL_FRAMEBUFFER_COMPLETE){fprintf(stderr,"FBO incomplete\n");return 4;}
 glViewport(0,0,W,H);
 auto f1=[&](const char*n,double v){GLint l=glGetUniformLocation(prog,n);if(l>=0)glUniform1f(l,(float)v);};
 auto i1=[&](const char*n,int v){GLint l=glGetUniformLocation(prog,n);if(l>=0)glUniform1i(l,v);};
 auto v3=[&](const char*n,std::vector<double>&v){GLint l=glGetUniformLocation(prog,n);if(l>=0)glUniform3f(l,v[0],v[1],v[2]);};
 auto v4=[&](const char*n,std::vector<double>&v){GLint l=glGetUniformLocation(prog,n);if(l>=0)glUniform4f(l,v[0],v[1],v[2],v[3]);};
 glUniform2f(glGetUniformLocation(prog,"R"),(float)W,(float)H);
 v3("camPos",U["camPos"]);v4("camU",U["camU"]);v4("camEf",U["camEf"]);v4("camEr",U["camEr"]);v4("camEu",U["camEu"]);
 for(const char*n:{"A","RPLUS","RISCO","F","EPS","STEPS","TSIM","SIGMA","CORR","NFL","RINGB","BR","TK","DOP","ROUT","DISKON","SPOTON"})f1(n,U[n][0]);
 i1("RK",(int)U["RK"][0]);i1("VIEW",(int)U["VIEW"][0]);i1("SKYMODE",(int)U["SKYMODE"][0]);v4("SPOT",U["SPOT"]);
 std::vector<float> fl(32*4,0.f);for(int i=0;i<32;i++){auto it=U.find("FL"+std::to_string(i));if(it!=U.end())for(int c=0;c<4;c++)fl[i*4+c]=(float)it->second[c];}
 glUniform4fv(glGetUniformLocation(prog,"FL"),32,fl.data());
 bool ssaa=argc>4&&std::string(argv[4])=="ssaa2";int frames=(argc>4&&!ssaa)?atoi(argv[4]):0; // jitter accumulation frames (0 = single sample, no jitter)
 std::vector<float> rgb((size_t)W*H*4),ordb((size_t)W*H*4);
 auto draw=[&](int mode,float jx,float jy,std::vector<float>&out){i1("OUTMODE",mode);glUniform2f(glGetUniformLocation(prog,"JIT"),jx,jy);glDrawArrays(GL_TRIANGLES,0,3);glFinish();glReadPixels(0,0,W,H,GL_RGBA,GL_FLOAT,out.data());};
 auto t0=std::chrono::steady_clock::now();
 if(ssaa){std::vector<float> acc((size_t)W*H*4,0.f),tmp((size_t)W*H*4);float o[4][2]={{-.25f,-.25f},{.25f,-.25f},{-.25f,.25f},{.25f,.25f}};for(int i=0;i<4;i++){draw(0,o[i][0],o[i][1],tmp);for(size_t k=0;k<acc.size();k++)acc[k]+=tmp[k];}for(size_t k=0;k<acc.size();k++)rgb[k]=acc[k]/4;draw(2,0,0,ordb);}
 else if(frames<=0){draw(0,0,0,rgb);draw(2,0,0,ordb);}
 else{ std::vector<float> acc((size_t)W*H*4,0.f),tmp((size_t)W*H*4);
   auto halton=[](int i,int b){double f=1,r=0;while(i>0){f/=b;r+=f*(i%b);i/=b;}return r;};
   for(int i=1;i<=frames;i++){draw(0,(float)(halton(i,2)-0.5),(float)(halton(i,3)-0.5),tmp);for(size_t k=0;k<acc.size();k++)acc[k]+=tmp[k];}
   for(size_t k=0;k<acc.size();k++)rgb[k]=acc[k]/frames; draw(2,0,0,ordb);}
 double dt=std::chrono::duration<double>(std::chrono::steady_clock::now()-t0).count();
 fprintf(stderr,"shader render %dx%d in %.1fs\n",W,H,dt);
 FILE*fo=fopen(argv[3],"wb");
 for(int j=0;j<H;j++){int y=H-1-j;for(int i=0;i<W;i++){size_t q=((size_t)y*W+i)*4;float o[8]={rgb[q],rgb[q+1],rgb[q+2],ordb[q],ordb[q+1]+ordb[q+2]+ordb[q+3],ordb[q+1],ordb[q+2],ordb[q+3]};fwrite(o,4,8,fo);}}
 fclose(fo);return 0;}
