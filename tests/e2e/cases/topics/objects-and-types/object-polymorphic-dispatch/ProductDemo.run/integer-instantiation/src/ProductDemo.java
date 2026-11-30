class Product<T> {
    final T value;

    Product(T value) { this.value = value; }
}

class ProductDemo {
    static int run(int x) {
        Product<Integer> box = new Product<Integer>(1);
        return x;
    }
}
