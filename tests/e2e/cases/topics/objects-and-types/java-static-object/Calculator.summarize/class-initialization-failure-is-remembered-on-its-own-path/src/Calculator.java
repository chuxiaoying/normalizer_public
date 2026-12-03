record Amount(int value) {
    static {
        if (true) {
            throw new IllegalStateException();
        }
    }
}

class Calculator {
    static int summarize(boolean preflight) {
        if (preflight) {
            try {
                new Amount(0).value();
            } catch (ExceptionInInitializerError ignored) {
            }
        }
        try {
            return new Amount(7).value();
        } catch (ExceptionInInitializerError firstFailure) {
            return 1;
        } catch (NoClassDefFoundError previousFailure) {
            return 2;
        }
    }
}
