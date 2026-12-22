/// Bind interrupt handlers and generate a type-level proof for driver constructors.
///
/// Enable the HAL's `rt` feature. Bind each vector only once in the application.
/// Multiple handlers on a shared vector must each service their own sources.
///
/// ```no_run
/// cvm_hal::bind_interrupts!(struct Irqs {
///     PORT => cvm_hal::exti::InterruptHandler;
/// });
/// ```
#[macro_export]
macro_rules! bind_interrupts {
    ($vis:vis struct $name:ident { $($irq:ident => $($handler:ty),+;)* }) => {
        #[derive(Copy, Clone)]
        $vis struct $name;

        $(
            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            unsafe extern "C" fn $irq() {
                $(
                    // SAFETY: this symbol is the PAC vector's interrupt entry point.
                    unsafe {
                        <$handler as $crate::interrupt::typelevel::Handler<
                            $crate::interrupt::typelevel::$irq
                        >>::on_interrupt();
                    }
                )+
            }

            $(
                // SAFETY: the entry point above calls this handler on every IRQ.
                unsafe impl $crate::interrupt::typelevel::Binding<
                    $crate::interrupt::typelevel::$irq, $handler
                > for $name {}
            )+
        )*
    };
}
