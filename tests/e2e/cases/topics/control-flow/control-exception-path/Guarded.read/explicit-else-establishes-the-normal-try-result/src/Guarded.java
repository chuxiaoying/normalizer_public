class NegativeValue extends RuntimeException {}

class Guarded {
    static int read(int value) {
        try {
            int result = 0;
            if (value < 0) {
                throw new NegativeValue();
            } else {
                result = value;
            }
            return result;
        } catch (NegativeValue ignored) {
            return 0;
        }
    }
}
