# native/x86_64_pe

Isolated Windows x86-64 PE32+ (`x86_64-pc-windows-msvc`) native AOT backend Plate.
Compiles Terrane `.trn` S-expression modules directly into standalone Windows `.exe` binaries
importing `kernel32.dll` and `ws2_32.dll` via IAT with zero MSVC, zero `link.exe`, and zero CRT.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 112 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 250
- Max file lines: <= 800
