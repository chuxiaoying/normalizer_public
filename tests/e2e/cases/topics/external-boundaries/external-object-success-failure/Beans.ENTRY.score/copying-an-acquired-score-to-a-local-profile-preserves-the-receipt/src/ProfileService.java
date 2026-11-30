import normalizer.intrinsics.N;

class Profile {
    int score;

    void copyScoreTo(Profile destination) {
        destination.score = score;
    }
}

class ProfileService {
    @N.External
    private final ProfileClient client;

    ProfileService(ProfileClient client) {
        this.client = client;
    }

    int score(int accountId) {
        Profile acquired = client.fetch(accountId);
        Profile local = new Profile();
        acquired.copyScoreTo(local);
        return local.score;
    }
}

class ProfileClient {
    native Profile fetch(int accountId) throws ProfileUnavailable;
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
