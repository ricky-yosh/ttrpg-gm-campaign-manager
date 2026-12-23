// Test-only, independent system SQLite. Resolve the runtime ABI lazily so
// non-storage trials need neither SQLite development headers nor a library.
// One connection and one statement at a time, in this single-threaded driver.
#include <dlfcn.h>
#include <stdint.h>
#include <string.h>

typedef struct sqlite3 sqlite3;
typedef struct sqlite3_stmt sqlite3_stmt;
static sqlite3 *db;
static sqlite3_stmt *stmt;
static void *lib;

#define API(X) \
    X(const char *, libversion, (void)) \
    X(int, open_v2, (const char *, sqlite3 **, int, const char *)) \
    X(int, close, (sqlite3 *)) \
    X(int, prepare_v2, (sqlite3 *, const char *, int, sqlite3_stmt **, const char **)) \
    X(int, bind_parameter_count, (sqlite3_stmt *)) \
    X(int, bind_text, (sqlite3_stmt *, int, const char *, int, void (*)(void *))) \
    X(int, column_count, (sqlite3_stmt *)) \
    X(int, column_type, (sqlite3_stmt *, int)) \
    X(int, column_bytes, (sqlite3_stmt *, int)) \
    X(const unsigned char *, column_text, (sqlite3_stmt *, int)) \
    X(const void *, column_blob, (sqlite3_stmt *, int)) \
    X(int, step, (sqlite3_stmt *)) \
    X(int, changes, (sqlite3 *)) \
    X(int, finalize, (sqlite3_stmt *))
#define DECLARE(type, name, args) static type (*sql_##name)args;
API(DECLARE)

int cgm_test_sql_init(uint8_t *version, size_t capacity) {
    if (!lib) {
#ifdef __APPLE__
        lib = dlopen("/usr/lib/libsqlite3.dylib", RTLD_NOW | RTLD_LOCAL);
#else
        lib = dlopen("libsqlite3.so.0", RTLD_NOW | RTLD_LOCAL);
#endif
        if (!lib) return -1;
#define LOAD(type, name, args) if (!(sql_##name = dlsym(lib, "sqlite3_" #name))) return -1;
        API(LOAD)
    }
    size_t n = strlen(sql_libversion());
    if (n > capacity) return -1;
    memcpy(version, sql_libversion(), n);
    return (int)n;
}
int cgm_test_sql_open(const char *path, size_t n) {
    // SQLITE_OPEN_READWRITE. A missing fixture must never become an empty DB.
    if (!lib || db || !n || path[n-1] || strlen(path) != n-1) return -1;
    return sql_open_v2(path, &db, 2, NULL);
}
int cgm_test_sql_close(void) {
    if (!db || stmt || sql_close(db)) return -1;
    db = NULL;
    return 0;
}
int cgm_test_sql_prepare(const char *query, size_t n) {
    const char *end = NULL;
    if (!db || stmt || !n || n > 1048576 || sql_prepare_v2(db, query, (int)n, &stmt, &end) ||
        !stmt || end != query+n) return -1;
    return sql_bind_parameter_count(stmt);
}
int cgm_test_sql_bind(int index, const char *data, size_t n) {
    if (!stmt || n > 1048576) return -1;
    return sql_bind_text(stmt, index, data, (int)n, (void (*)(void *))-1);
}
int cgm_test_sql_step(void) { return stmt ? sql_step(stmt) : -1; }
int cgm_test_sql_columns(void) { return stmt ? sql_column_count(stmt) : -1; }
int cgm_test_sql_kind(int i) { return sql_column_type(stmt, i); }
int cgm_test_sql_bytes(int i) { return sql_column_bytes(stmt, i); }
int cgm_test_sql_get(int i, uint8_t *out, size_t n) {
    const void *source = sql_column_type(stmt, i) == 4 ? sql_column_blob(stmt, i) : sql_column_text(stmt, i);
    if (n != (size_t)sql_column_bytes(stmt, i) || (!source && n)) return -1;
    if (n) memcpy(out, source, n);
    return 0;
}
int cgm_test_sql_finish(void) {
    if (!stmt || sql_finalize(stmt)) return -1;
    stmt = NULL;
    return sql_changes(db);
}
