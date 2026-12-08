class Entry {
    static int run() {
        byte[] bytes = { 3 };
        short[] shorts = { 3 };
        char[] chars = { 3 };
        long[] longs = { 3L };
        Object b = bytes;
        Object s = shorts;
        Object c = chars;
        Object l = longs;
        if (!(b instanceof byte[]) || b instanceof short[]) return 0;
        if (!(s instanceof short[]) || s instanceof char[]) return 0;
        if (!(c instanceof char[]) || c instanceof int[]) return 0;
        if (!(l instanceof long[]) || l instanceof byte[]) return 0;
        return 1;
    }
}
