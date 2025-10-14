(module
  ;; Import WASI functions from wasi_snapshot_preview1
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_read"
    (func $fd_read (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "environ_sizes_get"
    (func $environ_sizes_get (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "proc_exit"
    (func $proc_exit (param i32)))

  (memory 1)

  (func (export "_start")
    ;; This is a stub function that doesn't actually use the WASI imports
    ;; The purpose is to test WASI import detection in the translator
    nop
  )
)
