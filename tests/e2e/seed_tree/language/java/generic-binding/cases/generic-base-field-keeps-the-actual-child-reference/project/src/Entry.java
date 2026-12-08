class Label {}
class DiscountLabel extends Label {}
class Product<T> {
    T label;
    Product(T label) { this.label = label; }
}
class Entry {
    static int run() {
        DiscountLabel original = new DiscountLabel();
        Product<Label> product = new Product<Label>(original);
        return product.label == original ? 9 : 3;
    }
}
