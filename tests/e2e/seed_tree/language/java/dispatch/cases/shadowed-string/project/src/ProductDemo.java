class String { int len; }

class Product<T> {
    final T value;

    Product(T value) { this.value = value; }
}

class ProductDemo {
    static int run(int x) {
        Product<String> box = new Product<String>(null);
        return x;
    }
}
