// 上流の口を C の関数で出し直す翻訳単位。
//
// 上流のファイルの中だけで見える名前を使うので、unity_native.cpp を丸ごと取り込む。
#include "unity_native.cpp"

#include <cstdint>

extern "C" std::uint32_t nicx_shim_abi_version() { return 1; }
