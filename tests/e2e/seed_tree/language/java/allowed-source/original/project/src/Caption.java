class Caption {
    static String select(String value) {
        java.util.ArrayDeque<String> queue;
        java.util.HashMap<String, String> fields = new java.util.HashMap<>();
        fields.put("main", value);
        return fields.getOrDefault("main", "");
    }
}
