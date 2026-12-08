class Base { int initial; Base() { this.initial = 7; } }
class Product<T> extends Base {
    final T value;
    Product(T value) { this.value = value; }
}
class Entry {
    static int run(String value) {
        var product = new Product<>(value);
        return product.initial;
    }
}
