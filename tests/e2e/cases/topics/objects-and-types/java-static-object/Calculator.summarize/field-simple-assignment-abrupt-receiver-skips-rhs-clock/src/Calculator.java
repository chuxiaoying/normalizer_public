import normalizer.intrinsics.N;

class Calculator {
    static int sample() {
        long now = N.currentTimeMillis();
        return 9;
    }

    static int summarize() {
        int zero = 0;
        try {
            new Box(1 / zero).value = sample();
        } catch (ArithmeticException failure) {
            return 7;
        }
        return 0;
    }
}

class Box {
    int value;

    Box(int initial) {
        this.value = initial;
    }
}
