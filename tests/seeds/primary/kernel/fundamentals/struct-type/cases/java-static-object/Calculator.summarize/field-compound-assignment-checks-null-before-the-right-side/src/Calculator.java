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
        Box box = null;
        try {
            get(box).value += sample();
        } catch (NullPointerException failure) {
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
