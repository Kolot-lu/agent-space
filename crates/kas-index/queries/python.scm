(class_definition
  name: (identifier) @name) @definition.class

(function_definition
  name: (identifier) @name) @definition.function

(call
  function: (identifier) @reference)

(call
  function: (attribute
    attribute: (identifier) @reference))

(type
  (identifier) @reference)

(import_from_statement
  name: (dotted_name
    (identifier) @reference))

(aliased_import
  name: (dotted_name
    (identifier) @reference))
