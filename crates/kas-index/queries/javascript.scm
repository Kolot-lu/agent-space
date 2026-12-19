(class_declaration
  name: (identifier) @name) @definition.class

(class
  name: (identifier) @name) @definition.class

(function_declaration
  name: (identifier) @name) @definition.function

(generator_function_declaration
  name: (identifier) @name) @definition.function

(method_definition
  name: (property_identifier) @name) @definition.method

(lexical_declaration
  (variable_declarator
    name: (identifier) @name
    value: (arrow_function)) @definition.function)

(variable_declaration
  (variable_declarator
    name: (identifier) @name
    value: (arrow_function)) @definition.function)

(call_expression
  function: (identifier) @reference)

(call_expression
  function: (member_expression
    property: (property_identifier) @reference))

(new_expression
  constructor: (identifier) @reference)

(import_specifier
  name: (identifier) @reference)

(namespace_import
  (identifier) @reference)
