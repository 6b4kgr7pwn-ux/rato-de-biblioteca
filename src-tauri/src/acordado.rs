//! Durante uma tarefa longa, pede ao sistema para não dormir nem deixar o app de lado. Some sozinho no fim.

#[cfg(target_os = "macos")]
mod sistema {
    use objc2::{rc::Retained, runtime::ProtocolObject};
    use objc2_foundation::{ns_string, NSActivityOptions, NSObjectProtocol, NSProcessInfo};

    pub struct Acordado(Retained<ProtocolObject<dyn NSObjectProtocol>>);

    impl Acordado {
        pub fn novo() -> Self {
            Acordado(
                NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                    NSActivityOptions::UserInitiated,
                    ns_string!("Tarefa em andamento"),
                ),
            )
        }
    }

    impl Drop for Acordado {
        fn drop(&mut self) {
            // SEGURANÇA: é o mesmo aviso criado em `novo`, encerrado uma só vez.
            unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
        }
    }
}

#[cfg(windows)]
mod sistema {
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };

    pub struct Acordado(());

    impl Acordado {
        pub fn novo() -> Self {
            // SEGURANÇA: só muda o estado desta linha de trabalho, e `Drop` o devolve.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
            Acordado(())
        }
    }

    impl Drop for Acordado {
        fn drop(&mut self) {
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod sistema {
    pub struct Acordado;
    impl Acordado {
        pub fn novo() -> Self {
            Acordado
        }
    }
}

pub use sistema::Acordado;
