class Product<T> {
    T value;
    Product(T value) { this.value = value; }
    Product(Product<T> previous, T value) {
        previous.value = value;
        this.value = value;
    }
}
class Other<T> {
    T value;
    Other(T value) { this.value = value; }
}
class Entry {
    static String run(String value) {
        var previous = new Other<>(value);
        var product = new Product<>(previous, value);
        return product.value;
    }
}
