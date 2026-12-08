class Base { static int shared; }
class Product<T> extends Base {
    final T value;
    Product(T value) { this.value = value; }
}
class Entry {
    static String run(String value) {
        var product = new Product<>(value); return product.value;
    }
}
