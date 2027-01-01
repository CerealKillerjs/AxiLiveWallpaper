// Compiles one entry point of a .hlsl file with Microsoft's d3dcompiler. Used by build.sh.
// Usage: compile.exe <d3dcompiler.dll> <file.hlsl> <entry> <target> <output.cso>
#include <windows.h>
#include <d3dcompiler.h>
#include <stdio.h>
#include <stdlib.h>
int main(int argc, char **argv) {
    if (argc != 6) return 2;
    HMODULE dll = LoadLibraryA(argv[1]);
    pD3DCompile compile = dll ? (pD3DCompile)(void *)GetProcAddress(dll, "D3DCompile") : NULL;
    FILE *in = fopen(argv[2], "rb");
    if (!compile || !in) { fprintf(stderr, "cannot open the compiler or the source\n"); return 1; }
    static char source[1 << 20];
    size_t size = fread(source, 1, sizeof source, in);
    ID3DBlob *code = NULL, *errors = NULL;
    HRESULT hr = compile(source, size, argv[2], NULL, D3D_COMPILE_STANDARD_FILE_INCLUDE, argv[3], argv[4],
        D3DCOMPILE_OPTIMIZATION_LEVEL3 | D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_WARNINGS_ARE_ERRORS, 0, &code, &errors);
    if (errors) fprintf(stderr, "%s\n", (char *)errors->lpVtbl->GetBufferPointer(errors));
    if (FAILED(hr)) return 1;
    typedef HRESULT (WINAPI *Strip)(LPCVOID, SIZE_T, UINT, ID3DBlob **);
    Strip strip = (Strip)(void *)GetProcAddress(dll, "D3DStripShader");
    ID3DBlob *small = NULL;
    if (strip && SUCCEEDED(strip(code->lpVtbl->GetBufferPointer(code), code->lpVtbl->GetBufferSize(code), 7, &small))) code = small;
    FILE *out = fopen(argv[5], "wb");
    fwrite(code->lpVtbl->GetBufferPointer(code), 1, code->lpVtbl->GetBufferSize(code), out);
    return fclose(out);
}
