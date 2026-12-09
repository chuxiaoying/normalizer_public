class East {
    static class Box<T> {
        final T item;
        Box(T item) { this.item = item; }
    }
}

class West {
    static class Box<T> {
        final T item;
        Box(T item) { this.item = item; }
    }
}

class Quote {
    static String read(East.Box<String> eastBox, West.Box<String> westBox) {
        return eastBox.item;
    }
}
