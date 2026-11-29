class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (var i = 9L; i >= 2L; i -= 2L) { if (!(i != 5L)) break; answer += i; }
        return answer;
    }
}
