class Amount {
    String label = "blue";
}

class Calculator {
    static String summarize() {
        return new Amount().label;
    }
}
