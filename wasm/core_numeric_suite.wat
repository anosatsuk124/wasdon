(module
  (memory 1)
  (global $base (mut i32) (i32.const 0))

  (func $store_pair
    global.get $base
    i32.const 1
    i32.store
    global.get $base
    i32.const 2
    i32.store offset=4
    return
  )

  (func $load_first (result i32)
    global.get $base
    i32.load
    return
  )

  (func $load_second (result i32)
    global.get $base
    i32.load offset=4
    return
  )

  (export "store_pair" (func $store_pair))
  (export "load_first" (func $load_first))
  (export "load_second" (func $load_second))
)
