class Calculator {
    static int summarize(int value) {
        return Holder.INSTANCE.adjust(value) + Holder.INSTANCE.adjust();
    }
}

class Holder {
    int unrelated = 900;
    static final Offset INSTANCE = new Offset();
}

class Offset {
    public Offset() {}

    int adjust(int value) {
        return value + 3;
    }

    int adjust() {
        return 4;
    }
}
