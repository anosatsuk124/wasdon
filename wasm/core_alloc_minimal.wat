(;
 Minimal core/alloc test fixture
 Tests basic memory allocation and simple i32 store/load operations
 Represents minimal Rust core/alloc usage without stdlib
;)

(module
  (memory 1)
  (global $stack_ptr (mut i32) (i32.const 0))

  (func $init (;0;)
    ;; Initialize stack pointer
    i32.const 0
    global.set $stack_ptr
  )

  (func $store_value (;1;) (param $value i32)
    ;; Store value at stack pointer
    global.get $stack_ptr
    local.get $value
    i32.store
  )

  (func $load_value (;2;) (result i32)
    ;; Load value from stack pointer
    global.get $stack_ptr
    i32.load
  )

  (export "_start" (func $init))
  (export "store_value" (func $store_value))
  (export "load_value" (func $load_value))
)
