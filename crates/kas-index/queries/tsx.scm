(class_declaration
  name: (type_identifier) @name) @definition.class

(abstract_class_declaration
  name: (type_identifier) @name) @definition.class

(interface_declaration
  name: (type_identifier) @name) @definition.interface

(type_alias_declaration
  name: (type_identifier) @name) @definition.type

(enum_declaration
  name: (identifier) @name) @definition.enum

(function_declaration
  name: (identifier) @name) @definition.function

(function_signature
  name: (identifier) @name) @definition.function

(method_definition
  name: (property_identifier) @name) @definition.method

(method_signature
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

(type_identifier) @reference

(import_specifier
  name: (identifier) @reference)

(jsx_opening_element
  name: (identifier) @reference)

(jsx_self_closing_element
  name: (identifier) @reference)
