cmake_minimum_required(VERSION 3.20)
project(event-horizon LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

find_package(OpenGL REQUIRED)
find_package(glfw3 3.3 REQUIRED)
find_package(GLEW 2.1 REQUIRED)
find_package(OpenMP)
find_package(Threads REQUIRED)

set(IMGUI_DIR ${CMAKE_CURRENT_SOURCE_DIR}/third_party/imgui)
set(IMGUI_SOURCES
  ${IMGUI_DIR}/imgui.cpp
  ${IMGUI_DIR}/imgui_draw.cpp
  ${IMGUI_DIR}/imgui_tables.cpp
  ${IMGUI_DIR}/imgui_widgets.cpp
  ${IMGUI_DIR}/imgui_demo.cpp
  ${IMGUI_DIR}/backends/imgui_impl_glfw.cpp
  ${IMGUI_DIR}/backends/imgui_impl_opengl3.cpp)

add_executable(event-horizon
  src/main.cpp src/physics.cpp src/cpu.cpp src/gpu.cpp src/app.cpp ${IMGUI_SOURCES})
target_include_directories(event-horizon PRIVATE
  src ${IMGUI_DIR} ${IMGUI_DIR}/backends ${CMAKE_CURRENT_SOURCE_DIR}/third_party)
target_link_libraries(event-horizon PRIVATE
  OpenGL::GL glfw GLEW::GLEW Threads::Threads)
if(OpenMP_CXX_FOUND)
  target_link_libraries(event-horizon PRIVATE OpenMP::OpenMP_CXX)
endif()
target_compile_options(event-horizon PRIVATE -O3 -Wall -Wextra -Wno-unused-parameter)

add_executable(event-horizon-tests src/tests.cpp src/physics.cpp src/cpu.cpp)
target_include_directories(event-horizon-tests PRIVATE src)
target_link_libraries(event-horizon-tests PRIVATE Threads::Threads)
if(OpenMP_CXX_FOUND)
  target_link_libraries(event-horizon-tests PRIVATE OpenMP::OpenMP_CXX)
endif()
target_compile_options(event-horizon-tests PRIVATE -O3)

enable_testing()
add_test(NAME physics_and_cpu COMMAND event-horizon-tests)
