#include "Luau/CodeGen.h"
#include "lualib.h"
#include <cstdio>
#include <memory>

// Only the matching compiler's build-time output is accepted.
static constexpr unsigned char program[] = {
#include "program.inc"
};

int main()
{
    if (!Luau::CodeGen::isSupported())
    {
        std::fprintf(stderr, "Native code generation is unavailable on this CPU\n");
        return 1;
    }
    std::unique_ptr<lua_State, decltype(&lua_close)> state(luaL_newstate(), lua_close);
    lua_State* L = state.get();
    if (!L)
        return 1;
    Luau::CodeGen::create(L);
    luaL_openlibs(L);
    luaL_sandbox(L);
    luaL_sandboxthread(L);
    if (luau_load(L, "=program", reinterpret_cast<const char*>(program), sizeof(program), 0) != 0)
    {
        std::fprintf(stderr, "%s\n", lua_tostring(L, -1));
        return 1;
    }
    // Include the top-level chunk even for tiny, single-use scripts.
    auto result = Luau::CodeGen::compile(L, -1, Luau::CodeGen::CodeGen_ColdFunctions);
    if (result.hasErrors())
    {
        std::fprintf(stderr, "Native compilation failed: %s (%zu function failures)\n",
            Luau::CodeGen::toString(result.result).c_str(), result.protoFailures.size());
        return 1;
    }
    if (lua_pcall(L, 0, 0, 0) != 0)
    {
        const char* message = lua_tostring(L, -1);
        std::fprintf(stderr, "%s\n", message ? message : "Luau runtime error");
        return 1;
    }
}
