package kinds

const Limit = 3

var (
	count = 0
	other = 1
)

type Shape interface {
	Area() int
}

type Alias = Shape

func plain() {
	var local = 1
	_ = local
}

func (p *Point) Area() int { return 0 }
