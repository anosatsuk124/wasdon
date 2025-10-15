(module
  ;; Define function types
  (type $binary_op (func (param i32 i32) (result i32)))
  (type $unary_op (func (param i32) (result i32)))

  ;; Function table
  (table 4 funcref)
  (elem (i32.const 0) $add $sub $mul $double)

  ;; Add function: returns a + b
  (func $add (param $a i32) (param $b i32) (result i32)
    local.get $a
    local.get $b
    i32.add
  )

  ;; Subtract function: returns a - b
  (func $sub (param $a i32) (param $b i32) (result i32)
    local.get $a
    local.get $b
    i32.sub
  )

  ;; Multiply function: returns a * b
  (func $mul (param $a i32) (param $b i32) (result i32)
    local.get $a
    local.get $b
    i32.mul
  )

  ;; Double function: returns x * 2
  (func $double (param $x i32) (result i32)
    local.get $x
    i32.const 2
    i32.mul
  )

  ;; Test function that uses call_indirect to call add (index 0)
  (func $test_call_add (export "test_call_add") (result i32)
    i32.const 10
    i32.const 5
    i32.const 0  ;; table index for $add
    call_indirect (type $binary_op)
  )

  ;; Test function that uses call_indirect to call sub (index 1)
  (func $test_call_sub (export "test_call_sub") (result i32)
    i32.const 10
    i32.const 5
    i32.const 1  ;; table index for $sub
    call_indirect (type $binary_op)
  )

  ;; Test function that uses call_indirect to call mul (index 2)
  (func $test_call_mul (export "test_call_mul") (result i32)
    i32.const 10
    i32.const 5
    i32.const 2  ;; table index for $mul
    call_indirect (type $binary_op)
  )

  ;; Test function that uses call_indirect with dynamic selector
  (func $test_dynamic_dispatch (export "test_dynamic_dispatch") (param $op i32) (result i32)
    i32.const 7
    i32.const 3
    local.get $op
    call_indirect (type $binary_op)
  )
)
