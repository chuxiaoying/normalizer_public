class Item {
    final int v;

    @Deprecated
    Item(int v) { this.v = v; }
}

class Demo {
    static final Demo INSTANCE = new Demo();

    int run(int x) {
        Item item = new Item(x);
        return item.v;
    }
}
