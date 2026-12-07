# Dart Type Promotion Limitations and Workarounds

## Overview
Dart uses flow analysis to automatically promote variable types when non-null checks (`!= null`) or type checks (`is Subtype`) are performed.

## Why Public Class Fields Cannot Be Promoted
1. **Dynamic Getter Overrides**: Subclasses can override a field with a custom getter that returns non-null on one read and null on a subsequent read.
2. **Concurrency and Mutation**: External callbacks or reentrant code might mutate fields between check and access.

## Solutions and Workarounds
1. **Local Variable Shadowing**: Copy the field to a local variable (`final url = avatarUrl; if (url != null) ...`). Local variables are safe from subclass overrides and getter re-evaluation.
2. **Private Final Fields (Dart 3.2+)**: Private final fields (`final String? _token;`) can automatically promote if no conflicting getter exists in the same library.
3. **Pattern Matching Case Binding (Dart 3)**: Use pattern matching (`if (profile.avatarUrl case final String url)`).
