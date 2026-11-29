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
        Box box = new Box(2);
        get(box).value += sample();
        return box.value;
    }
}

class Box {
    int value;

    Box(int initial) {
        this.value = initial;
    }
}
