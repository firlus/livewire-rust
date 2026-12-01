//! Translated from upstream `src/Mechanisms/HandleComponents/SecurityPolicyUnitTest.php`.
//!
//! No test is translated: all twelve are skipped. `SecurityPolicy` is a deny list of PHP
//! classes (`Illuminate\Console\Command`, `Symfony\Component\Process\Process`, ...) that a
//! synthesizer must not instantiate from the class name in a snapshot's metadata. Nothing here
//! instantiates a type named by a payload: a snapshot's data is deserialised into the one
//! component type its signed name is registered for, and the only metadata tuple `hydrate`
//! understands is the array one.
