class Product<T> {
    T label;
    Product(T label) { this.label = label; }
    Product(Product<T> peer, T label) { peer.label = label; this.label = label; }
}
class Entry {
    static int run() {
        Product<String> peer = new Product<String>("old");
        new Product<Object>(peer, "new");
        return 7;
    }
}
