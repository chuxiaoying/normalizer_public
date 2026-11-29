final class Step {
    int advance(int value) {
        return value + 1;
    }
}

class Counter {
    private Step step;

    Counter(Step step) {
        this.step = step;
    }

    int read(int value) {
        int result = step.advance(value);
        this.step = null;
        return result;
    }
}

class Beans {
    static final Counter ENTRY = new Counter(new Step());
}
