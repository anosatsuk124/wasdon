(module
  (memory 1)
  (func (export "test_bulk_memory")
    ;; memory.fill - bulk memory operation (unsupported)
    i32.const 0    ;; destination offset
    i32.const 42   ;; value to fill
    i32.const 100  ;; size
    memory.fill

    ;; memory.copy - bulk memory operation (unsupported)
    i32.const 100  ;; destination
    i32.const 0    ;; source
    i32.const 50   ;; size
    memory.copy
  )
)
