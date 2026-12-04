import normalizer.intrinsics.N;

class Calculator {
    static int sample() {
        long now = N.currentTimeMillis();
        return 9;
    }

    static Box get(Box original) {
        long now = N.currentTimeMillis();
        return original;
    }

    static int summarize() {
        int zero = 0;
        Box box = new Box(2);
        try {
            get(box).value /= zero;
        } catch (ArithmeticException failure) {
            return box.value;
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
