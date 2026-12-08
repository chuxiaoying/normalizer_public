class Item {
    final int value;

    Item(int v) {
        int t = v;
        this.value = t;
    }
}

class Demo {
    static int run(int x) { return new Item(x + 1).value; }
}
