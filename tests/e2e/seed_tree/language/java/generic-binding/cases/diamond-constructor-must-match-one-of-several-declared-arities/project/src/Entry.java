class Product<T> {
    final T value;
    Product(T value) { this.value = value; }
    Product(T value, int count) { this.value = value; }
}
class Entry {
    static String run(String value) {
        var product = new Product<>(value, 1, 2);
        return product.value;
    }
}
