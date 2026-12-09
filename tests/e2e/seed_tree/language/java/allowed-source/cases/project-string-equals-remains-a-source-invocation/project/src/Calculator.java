class String {
    boolean equals(String sameNamed) { return false; }
}

class Calculator {
    static boolean summarize() {
        String value = new String();
        return value.equals(value);
    }
}
