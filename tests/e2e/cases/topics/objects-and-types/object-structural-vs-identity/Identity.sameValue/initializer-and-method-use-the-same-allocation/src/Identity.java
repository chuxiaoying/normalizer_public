class Box {
    int value = 7;

    Box(int amount, boolean fail) {
        if (fail) throw new IllegalArgumentException();
        value += amount;
    }

    int read() {
        return value;
    }
}

class Identity {
    static int sameValue(int amount, boolean fail) {
        Box box = new Box(amount, fail);
        return box.read();
    }
}
