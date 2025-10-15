(module
  (memory 1)
  (global $counter (mut i32) (i32.const 0))

  ;; Test block
  (func $test_block (export "test_block") (result i32)
    (block $my_block (result i32)
      (i32.const 42)
      br $my_block
      (i32.const 99)  ;; unreachable
    )
  )

  ;; Test loop
  (func $test_loop (export "test_loop") (result i32)
    (local $i i32)
    (local.set $i (i32.const 0))
    (loop $my_loop
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $my_loop (i32.lt_s (local.get $i) (i32.const 5)))
    )
    (local.get $i)
  )

  ;; Test if without else
  (func $test_if_no_else (export "test_if_no_else") (param $x i32) (result i32)
    (if (i32.gt_s (local.get $x) (i32.const 10))
      (then
        (return (i32.const 1))
      )
    )
    (i32.const 0)
  )

  ;; Test if with else
  (func $test_if_with_else (export "test_if_with_else") (param $x i32) (result i32)
    (if (result i32) (i32.gt_s (local.get $x) (i32.const 10))
      (then
        (i32.const 1)
      )
      (else
        (i32.const 0)
      )
    )
  )
)
