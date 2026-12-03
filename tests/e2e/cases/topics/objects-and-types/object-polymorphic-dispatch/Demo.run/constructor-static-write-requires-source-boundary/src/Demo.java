class Item {
    final int value;
    static int other;

    Item(int v) {
        this.value = v;
        other = v;
    }
}

class Demo {
    static int run(int x) {
        new Item(x);
        return x;
    }
}
