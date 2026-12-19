; Definitions
(mod_item
  name: (identifier) @name) @definition.module

(struct_item
  name: (type_identifier) @name) @definition.struct

(enum_item
  name: (type_identifier) @name) @definition.enum

(trait_item
  name: (type_identifier) @name) @definition.trait

(type_item
  name: (type_identifier) @name) @definition.type

(function_item
  name: (identifier) @name) @definition.function

(function_signature_item
  name: (identifier) @name) @definition.method

(const_item
  name: (identifier) @name) @definition.const

(static_item
  name: (identifier) @name) @definition.static

; References: calls, types, imports
(call_expression
  function: (identifier) @reference)

(call_expression
  function: (scoped_identifier
    name: (identifier) @reference))

(call_expression
  function: (field_expression
    field: (field_identifier) @reference))

(macro_invocation
  macro: (identifier) @reference)

(type_identifier) @reference

(use_list
  (identifier) @reference)

(scoped_use_list
  path: (identifier) @reference)

(use_as_clause
  path: (identifier) @reference)
