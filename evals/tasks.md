# AI tasks

Fifty tasks that measure how well a model writes Kariri when all it knows is the [guide](../docs/guide.md). The syntax passes if a model solves at least 40 of them in up to three attempts, seeing only the errors of `kariri check` between attempts.

An answer is one `.kri` file with everything it needs. It must pass `kariri check` and contain the code below its title. [grade.py](grade.py) verifies both. Programs with text, lists or records cannot run yet, so whether the answer does what was asked is reviewed by hand. The outcome is in [results.md](results.md).

## Plain code

### 01 Sum of the even numbers in a list
`fn sum_even(ns: [Int]) -> Int`

### 02 Whether a text reads the same backwards, ignoring case and spaces
`fn is_palindrome(text: Str) -> Bool`

### 03 The nth Fibonacci number, with a loop
`fn fibonacci(n: Int) -> Int`

### 04 Whether a number is prime
`fn is_prime(n: Int) -> Bool`

### 05 The most frequent word of a text, or none if it is empty
`fn top_word(text: Str) -> Str?`

### 06 Binary search in a sorted list: the position of the target, or none
`fn search(ns: [Int], target: Int) -> Int?`

### 07 Positions of the two numbers that add up to the target, in linear time
`fn two_sum(ns: [Int], target: Int) -> (Int, Int)?`

### 08 Whether the brackets `()[]{}` of a text are balanced, with a stack
`fn is_balanced(text: Str) -> Bool`

### 09 Numbers from 1 to n as text, with Fizz for multiples of 3, Buzz for 5 and FizzBuzz for both
`fn fizz_buzz(n: Int) -> [Str]`

### 10 The transpose of a matrix
`fn transpose(rows: [[Int]]) -> [[Int]]`

### 11 Run-length encoding: "aaab" becomes "a3b1"
`fn encode(text: Str) -> Str`

### 12 The average of a list, or none if it is empty
`fn average(ns: [Float]) -> Float?`

### 13 Read "key=value" pairs separated by ";" into a map, and fail if a pair has no "="
`fn parse_pairs(text: Str) -> {Str: Str}!`

### 14 Sum the numbers of a text separated by commas, and fail if one is not a number
`fn sum_text(text: Str) -> Int!`

### 15 Group words that are anagrams of each other
`fn anagrams(words: [Str]) -> [[Str]]`

### 16 Merge two sorted lists into one sorted list, without calling sort
`fn merge(a: [Int], b: [Int]) -> [Int]`

## Types and matching

### 17 A Shape that is a circle, a rectangle or a triangle, and its area
`fn area(shape: Shape) -> Float`

### 18 A Payment by cash, card with its last digits, or pix with its key, and a sentence that describes it
`fn describe(payment: Payment) -> Str`

### 19 An Employee with name, department and salary, and the total salary of each department
`fn payroll(people: [Employee]) -> {Str: Money}`

### 20 The three best paid employees of a list
`fn best_paid(people: [Employee]) -> [Employee]`

### 21 A traffic light with three colors and the color that comes next
`fn next(light: Light) -> Light`

### 22 A Cart with items of price and quantity, and its total with 10% off above 100 dollars
`fn total(cart: Cart) -> Money`

### 23 A Profile with an optional nickname, and the name to show: the nickname or else the name
`fn display_name(profile: Profile) -> Str`

### 24 A Command read from text such as "add 5", "remove 2" or "clear", which fails on anything else
`fn parse_command(text: Str) -> Command!`

### 25 A bank Account with a balance, and a withdrawal that fails if there is not enough money
`fn withdraw(account: Account, amount: Money) -> Account!`

### 26 How long ago a moment was: "3 days ago", "2 hours ago" or "just now"
`fn time_ago(moment: Time) -> Str`

## Services

### 27 A public API that creates, lists, finds and deletes notes with title and text
`table Note`

### 28 A public URL shortener: create a link with a code, and find the address by the code, failing with 404
`table Link`

### 29 A to-do API in which each user sees and changes only their own tasks, with a key in a header
`api /tasks auth`

### 30 A public product search by optional category and maximum price, with the cheapest first
`table Product`

### 31 A blog with posts and comments: create a comment on a post that must exist, and list the comments of a post
`table Comment`

### 32 A stock API: remove a quantity of a product, and fail with 409 if there is not enough
`table Stock`

### 33 A public newsletter sign-up that refuses an email that already exists and sends a welcome email through a queue
`queue welcome`

### 34 A poll: vote for an option, and count the votes of each option
`table Vote`

### 35 A daily job, at 2 in the morning, that deletes sessions created more than 30 days ago
`cron "0 2 * * *"`

### 36 An order API with the states pending, shipped and delivered, in which an order only moves to the next state
`table Order`

### 37 An API for administrators only, which fails with 403 for other users, to list all users
`api /admin auth`

### 38 A room booking API that refuses a booking that overlaps another one in the same room
`table Booking`

### 39 An API that pages through articles, newest first, with a page number and a page size of up to 50
`table Article`

### 40 A test of a public API that creates a contact, reads it back and compares the name
`test "`

## Network, concurrency and AI

### 41 Download pages at the same time, at most 5 at once, and give the size of each one, or none if it failed
`fn sizes(urls: [Str]) -> [Int?]`

### 42 Read a User from the JSON of an address, with a time limit of 3 seconds
`fn fetch_user(url: Str) -> User!`

### 43 Call an address up to 3 times until it answers with status 200, and fail otherwise
`fn fetch_with_retry(url: Str) -> Str!`

### 44 Call a payment service with a secret token from the environment, and fail if the status is not 201
`fn charge(order: Id, amount: Money) -> Unit!`

### 45 An actor that limits each key to a number of calls
`actor Limiter`

### 46 An actor that keeps the score of each player and gives the leader
`actor Scores`

### 47 An AI function that classifies the feeling of a review as positive, neutral or negative, used by an API that saves reviews
`ai feeling(text: Str) -> Feeling`

### 48 An AI function that extracts the name, company and email of a message into a record, with a budget of 2 cents
`ai extract(text: Str) -> Contact`

### 49 An AI assistant that answers about orders and can use a function that finds an order
`ai assistant(question: Str) -> Str`

### 50 A test of an API that uses an AI function, with the function replaced by a fixed answer
`mock`
