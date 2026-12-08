class Base { int initial; Base() { initial = 7; } }
class Quote {
    final int points;
    Quote(int points) { this.points = points; }
}
class Product<T> extends Base {
    final T value;
    Product(T value) { this.value = value; }
}
class Entry {
    static int run(String label, int points) {
        var textProduct = new Product<>(label);
        var quoteProduct = new Product<>(new Quote(points));
        return textProduct.initial + quoteProduct.initial + quoteProduct.value.points;
    }
}
